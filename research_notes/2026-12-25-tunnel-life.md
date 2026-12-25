# How long iOS keeps a way open over which nothing goes

Question: a locked phone is let go and only the tunnel stays (`mac/src/serve/asleep.rs`). Does iOS close it for being idle? Away
from home a new one is not to be had until the phone is on some Wi-Fi.

Read in the phone's own code, iOS 27.2 (24B5110a), `RemotePairingDevice.framework` as Xcode copied it from the phone to
`~/Library/Developer/Xcode/iOS DeviceSupport`: its messages, and the table of settings with their defaults in `__data`
(0x2733362e8 and what follows). Nothing of it was run.

| Setting | Default | What it means here |
|---|---|---|
| `tunnelKeepaliveIdle`, `Interval`, `Count` | 10 s, 5 s, 3 | The phone itself knocks at the Mac after 10 s without a word, and gives the tunnel up when three knocks in a row are not answered: 25 s without a network cost the way |
| `controlChannelKeepaliveIdle`, `Interval`, `Count` | 10 s, 5 s, 3 | The same for the first connection, over which the Mac was let in |
| `nonViableConnectionPolicy` | 3 s | A connection whose network path is gone is cancelled after three seconds unless the path comes back |
| `deviceTunnelKeepWiFiAlive` | off | The tunnel does not keep the phone's Wi-Fi awake |
| `hostTunnelHeartbeatInterval` | 30 s | What Apple's own Mac sends; the phone has no setting that asks for it |

- There is no setting and no message for a tunnel that was idle for too long. "Connection exceeded maximum permitted duration" is
  about connections over Bluetooth only (`BluetoothLEConnectionControlChannelTransport.swift`).
- So a rest does not cost the way. What does is a gap in the phone's network while it is awake, whether it rests or not.
- A silent tunnel is not free: the phone knocks every ten seconds for as long as it is awake for something else. What that costs
  has to be measured on the phone.

Not proved yet: a rest of an hour on the phone, and what it draws meanwhile.
