// This phone in its owner's Tailscale network, for the tunnel of the app (ios/Route). iOS runs one tunnel at a time, so the one of Freefall
// does the work of Tailscale's own app as well. Swift reaches it through the C calls in main.go.
package main

import (
	"context"
	"encoding/json"
	"errors"
	"os"
	"runtime/debug"
	"sync"
	"time"

	"github.com/tailscale/wireguard-go/tun"
	"tailscale.com/client/local"
	"tailscale.com/envknob"
	"tailscale.com/ipn"
	"tailscale.com/logtail"
	"tailscale.com/net/netmon"
	"tailscale.com/tsnet"
	"tailscale.com/types/logger"
)

const mtu = 1280

// iOS ends a tunnel that takes more than 50 MB, and the engine that reads the screen lives there, too.
const mostMemory = 24 << 20

// Told is what whoever runs the tunnel hears.
type Told struct {
	State     string   `json:"state,omitempty"`
	LoginURL  string   `json:"login_url,omitempty"`
	Addresses []string `json:"addresses,omitempty"`
	Routes    []string `json:"routes,omitempty"`
	Suffix    string   `json:"suffix,omitempty"`
	Failed    string   `json:"failed,omitempty"`
}

// wire is the tunnel as Tailscale sees it: what iOS wants to send is read from it, and what came is written to it.
type wire struct {
	out    chan []byte
	in     func([]byte)
	events chan tun.Event
	closed chan struct{}
	once   sync.Once
}

func (w *wire) File() *os.File             { return nil }
func (w *wire) MTU() (int, error)          { return mtu, nil }
func (w *wire) Name() (string, error)      { return "freefall", nil }
func (w *wire) Events() <-chan tun.Event   { return w.events }
func (w *wire) BatchSize() int             { return 1 }
func (w *wire) Close() error               { w.once.Do(func() { close(w.closed); close(w.events) }); return nil }

func (w *wire) Read(slab []byte, packets []tun.ReadPacket) (int, error) {
	select {
	case packet := <-w.out:
		packets[0] = tun.ReadPacket{Offset: tun.ReadPacketSpacing, Size: copy(slab[tun.ReadPacketSpacing:len(slab)-tun.ReadPacketSpacing], packet)}
		return 1, nil
	case <-w.closed:
		return 0, os.ErrClosed
	}
}

func (w *wire) Write(bufs [][]byte, offset int) (int, error) {
	for _, buf := range bufs {
		w.in(buf[offset:])
	}
	return len(bufs), nil
}

// Node is one connection to the network.
type Node struct {
	server *tsnet.Server
	client *local.Client
	wire   *wire
	stop   context.CancelFunc
}

// Start joins the network with what is kept in dir. `in` gets every packet for this phone, `tell` everything else.
func Start(dir, hostname, control string, in func([]byte), tell func(string)) (*Node, error) {
	debug.SetGCPercent(10)
	debug.SetMemoryLimit(mostMemory)
	envknob.SetNoLogsNoSupport()
	logtail.Disable()
	w := &wire{out: make(chan []byte, 256), in: in, events: make(chan tun.Event, 4), closed: make(chan struct{})}
	w.events <- tun.EventUp
	server := &tsnet.Server{Dir: dir, Hostname: hostname, ControlURL: control, Tun: w, Logf: logger.Discard, UserLogf: logger.Discard}
	if err := server.Start(); err != nil {
		return nil, err
	}
	client, err := server.LocalClient()
	if err != nil {
		return nil, errors.Join(err, server.Close())
	}
	ctx, stop := context.WithCancel(context.Background())
	say := func(told Told) {
		if line, err := json.Marshal(told); err == nil {
			tell(string(line))
		}
	}
	go func() {
		for ctx.Err() == nil {
			watcher, err := client.WatchIPNBus(ctx, ipn.NotifyInitialState|ipn.NotifyPeerChanges|ipn.NotifyNoNetMap)
			for err == nil {
				var news ipn.Notify
				if news, err = watcher.Next(); err != nil {
					watcher.Close()
					break
				}
				if news.BrowseToURL != nil {
					say(Told{LoginURL: *news.BrowseToURL})
				}
				if news.State != nil {
					say(Told{State: news.State.String()})
				}
				isUp := news.State != nil && *news.State == ipn.Running
				if !isUp && news.SelfChange == nil && len(news.PeersChanged) == 0 {
					continue
				}
				status, err := client.Status(ctx)
				if err != nil || status.Self == nil {
					continue
				}
				told := Told{}
				if status.CurrentTailnet != nil {
					told.Suffix = status.CurrentTailnet.MagicDNSSuffix
				}
				for _, address := range status.TailscaleIPs {
					told.Addresses = append(told.Addresses, address.String())
				}
				for _, peer := range status.Peer {
					if peer.PrimaryRoutes == nil {
						continue
					}
					for _, route := range peer.PrimaryRoutes.All() {
						told.Routes = append(told.Routes, route.String())
					}
				}
				say(told)
			}
			time.Sleep(time.Second)
		}
	}()
	return &Node{server, client, w, stop}, nil
}

// Login asks for a page on which the owner lets this phone in. It comes as Told.LoginURL.
func (n *Node) Login() {
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()
	n.client.StartLoginInteractive(ctx)
}

// Out takes a packet that iOS wants to send. One that nobody has room for is dropped, as on any network.
func (n *Node) Out(packet []byte) {
	select {
	case n.wire.out <- append([]byte(nil), packet...):
	default:
	}
}

// Moved tells which interface leads outside now. On iOS nobody else tells Tailscale.
func (n *Node) Moved(name string) {
	netmon.UpdateLastKnownDefaultRouteInterface(name)
	if monitor := n.server.Sys().NetMon.Get(); monitor != nil {
		monitor.InjectEvent()
	}
	if socket := n.server.Sys().MagicSock.Get(); socket != nil {
		socket.Rebind()
		socket.ReSTUN("moved")
	}
}

func (n *Node) Stop() {
	n.stop()
	n.wire.Close()
	// it may wait for minutes for a socket of the system, and nobody needs it any more
	go n.server.Close()
}
