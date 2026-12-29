# tailnet

The network module of Freefall's packet tunnel. It puts the phone into its owner's Tailscale network, is written in Go, and
is called from Swift through a C interface.

iOS runs one tunnel at a time, so this module does the work of Tailscale's own app as well. Routing, encryption and key
exchange are the Tailscale library's (`tsnet`, `wireguard-go`). Written here is what the library leaves to the app on iOS:

| File | What it does |
|---|---|
| `node.go` | implements the TUN interface (`tun.Device`) between iOS and the library, starts the node, answers the names of the network on the phone and tells the library when the phone changes networks |
| `main.go` | the C interface for Swift: start, a packet out, the network changed, sign in |
| `memory.go` | tells how much of the memory is Go's |

**The way of a packet.** `tailnet_out` takes a packet from iOS and never waits. It copies it into a queue of 256 packets and
drops what does not fit, as any network does. The library reads that queue through the TUN interface. Packets for the phone
come back through a callback.

**When the phone changes networks.** On iOS nobody else tells the library. `tailnet_moved` names the interface that leads
outside now, and the module binds the sockets anew and asks again for the public address (STUN).

**Memory.** iOS ends a tunnel that takes more than 50 MB, and the engine that reads the screen lives in the same process. Go is
held to 24 MB.

## Test

```sh
go vet .
go test . -run TestPhone -count=1 -timeout 120s
```

`TestPhone` runs a control server and a second node on the same Mac. The phone's side runs in a process of its own, so that its
memory can be measured. It sends UDP packets as iOS would hand them over, changes the network in the middle and checks that
the answers still come.
