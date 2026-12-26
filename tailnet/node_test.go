package main

import (
	"bufio"
	"context"
	"encoding/binary"
	"encoding/json"
	"fmt"
	"io"
	"net/http/httptest"
	"net/netip"
	"os"
	"os/exec"
	"strings"
	"testing"
	"time"

	"golang.org/x/net/dns/dnsmessage"
	"tailscale.com/net/netns"
	"tailscale.com/tailcfg"
	"tailscale.com/tsnet"
	"tailscale.com/tstest/integration"
	"tailscale.com/tstest/integration/testcontrol"
	"tailscale.com/types/logger"
)

func sum(data []byte, start uint32) uint16 {
	for i := 0; i+1 < len(data); i += 2 {
		start += uint32(binary.BigEndian.Uint16(data[i:]))
	}
	if len(data)%2 == 1 {
		start += uint32(data[len(data)-1]) << 8
	}
	for start > 0xffff {
		start = start>>16 + start&0xffff
	}
	return ^uint16(start)
}

// udp is an IPv4 packet as iOS would hand it to the tunnel.
func udp(from, to netip.AddrPort, text []byte) []byte {
	p := make([]byte, 28+len(text))
	p[0], p[8], p[9] = 0x45, 64, 17
	binary.BigEndian.PutUint16(p[2:], uint16(len(p)))
	copy(p[12:], from.Addr().AsSlice())
	copy(p[16:], to.Addr().AsSlice())
	binary.BigEndian.PutUint16(p[10:], sum(p[:20], 0))
	binary.BigEndian.PutUint16(p[20:], from.Port())
	binary.BigEndian.PutUint16(p[22:], to.Port())
	binary.BigEndian.PutUint16(p[24:], uint16(8+len(text)))
	copy(p[28:], text)
	pseudo := uint32(17 + 8 + len(text))
	for i := 12; i < 20; i += 2 {
		pseudo += uint32(binary.BigEndian.Uint16(p[i:]))
	}
	binary.BigEndian.PutUint16(p[26:], sum(p[20:], pseudo))
	return p
}

// The phone alone in a process, so that its memory can be told.
func TestChild(t *testing.T) {
	control, peer := os.Getenv("CONTROL"), os.Getenv("PEER")
	if control == "" {
		t.Skip("run by TestPhone")
	}
	netns.SetEnabled(false)
	came, told := make(chan []byte, 4096), make(chan Told, 64)
	start := time.Now()
	n, err := Start(t.TempDir(), "phone", control, func(p []byte) { came <- append([]byte(nil), p...) }, func(line string) {
		var one Told
		json.Unmarshal([]byte(line), &one)
		told <- one
	})
	if err != nil {
		t.Fatal(err)
	}
	var own netip.Addr
	for !own.IsValid() || own.Is6() {
		select {
		case one := <-told:
			for _, a := range one.Addresses {
				if p := netip.MustParseAddr(a); p.Is4() {
					own = p
				}
			}
		case <-time.After(20 * time.Second):
			t.Fatal("no address")
		}
	}
	fmt.Printf("SAY up after %v as %v\n", time.Since(start).Round(time.Millisecond), own)
	me, there := netip.AddrPortFrom(own, 40000), netip.AddrPortFrom(netip.MustParseAddr(peer), 9999)
	ask := func(to netip.AddrPort, text []byte) []byte {
		for range 40 {
			n.Out(udp(me, to, text))
			select {
			case p := <-came:
				if len(p) > 28 && p[9] == 17 {
					return p[28:]
				}
			case <-time.After(250 * time.Millisecond):
			}
		}
		t.Fatalf("nobody answers at %v", to)
		return nil
	}
	if got := string(ask(there, []byte("hello"))); got != "hello" {
		t.Fatal(got)
	}
	fmt.Println("SAY a packet went there and back")
	query := dnsmessage.Message{Header: dnsmessage.Header{ID: 7, RecursionDesired: true}, Questions: []dnsmessage.Question{{Name: dnsmessage.MustNewName("mac.tail-scale.ts.net."), Type: dnsmessage.TypeA, Class: dnsmessage.ClassINET}}}
	packed, _ := query.Pack()
	var answer dnsmessage.Message
	if err := answer.Unpack(ask(netip.MustParseAddrPort("100.100.100.100:53"), packed)); err != nil {
		t.Fatal(err)
	}
	fmt.Printf("SAY names: %v, %d answers\n", answer.RCode, len(answer.Answers))
	fmt.Println("MEASURE quiet")
	io.ReadFull(os.Stdin, make([]byte, 1))
	big, sent, got := make([]byte, 1200), 0, 0
	for deadline := time.Now().Add(8 * time.Second); time.Now().Before(deadline); {
		for range 16 {
			n.Out(udp(me, there, big))
			sent++
		}
		for more := true; more; {
			select {
			case <-came:
				got++
			case <-time.After(300 * time.Microsecond):
				more = false
			}
		}
	}
	fmt.Printf("SAY %d MB out, %d MB back in 8 s\n", sent*1200>>20, got*1200>>20)
	fmt.Println("MEASURE busy")
	io.ReadFull(os.Stdin, make([]byte, 1))
	n.Moved("en0")
	if string(ask(there, []byte("still"))) == "" {
		t.Fatal("gone")
	}
	fmt.Println("SAY it goes on after the network changed")
	n.Stop()
}

func TestPhone(t *testing.T) {
	if os.Getenv("CONTROL") != "" {
		t.Skip("the child")
	}
	netns.SetEnabled(false)
	control := &testcontrol.Server{DERPMap: integration.RunDERPAndSTUN(t, logger.Discard, "127.0.0.1"), DNSConfig: &tailcfg.DNSConfig{Proxied: true}, MagicDNSDomain: "tail-scale.ts.net", Logf: logger.Discard}
	control.HTTPTestServer = httptest.NewUnstartedServer(control)
	control.HTTPTestServer.Start()
	defer control.HTTPTestServer.Close()
	mac := &tsnet.Server{Dir: t.TempDir(), Hostname: "mac", ControlURL: control.HTTPTestServer.URL, Logf: logger.Discard, UserLogf: logger.Discard}
	ctx, cancel := context.WithTimeout(context.Background(), 50*time.Second)
	defer cancel()
	status, err := mac.Up(ctx)
	if err != nil {
		t.Fatal(err)
	}
	defer mac.Close()
	socket, err := mac.ListenPacket("udp", netip.AddrPortFrom(status.TailscaleIPs[0], 9999).String())
	if err != nil {
		t.Fatal(err)
	}
	go func() {
		buf := make([]byte, 2048)
		for {
			n, from, err := socket.ReadFrom(buf)
			if err != nil {
				return
			}
			socket.WriteTo(buf[:n], from)
		}
	}()
	child := exec.CommandContext(ctx, os.Args[0], "-test.run=^TestChild$", "-test.v")
	child.Env = append(os.Environ(), "CONTROL="+control.HTTPTestServer.URL, "PEER="+status.TailscaleIPs[0].String())
	out, _ := child.StdoutPipe()
	in, _ := child.StdinPipe()
	child.Stderr = os.Stderr
	if err := child.Start(); err != nil {
		t.Fatal(err)
	}
	for lines := bufio.NewScanner(out); lines.Scan(); {
		line := lines.Text()
		if strings.HasPrefix(line, "SAY") || strings.Contains(line, "node_test.go") {
			t.Log(line)
		}
		if when, is := strings.CutPrefix(line, "MEASURE "); is {
			time.Sleep(3 * time.Second)
			footprint, _ := exec.Command("/usr/bin/footprint", "-p", fmt.Sprint(child.Process.Pid)).CombinedOutput()
			for _, one := range strings.Split(string(footprint), "\n") {
				if strings.Contains(one, "phys_footprint") {
					t.Log(when, strings.TrimSpace(one))
				}
			}
			in.Write([]byte{1})
		}
	}
	if err := child.Wait(); err != nil {
		t.Fatal(err)
	}
}
