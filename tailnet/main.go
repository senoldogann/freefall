package main

/*
#include <stddef.h>
#include <stdlib.h>

typedef void (*tailnet_packet)(const void *packet, size_t length, void *context);
typedef void (*tailnet_told)(const char *line, void *context);

static void tailnet_pass(tailnet_packet in, const void *packet, size_t length, void *context) { in(packet, length, context); }
static void tailnet_say(tailnet_told tell, const char *line, void *context) { tell(line, context); }
*/
import "C"

import (
	"encoding/json"
	"sync"
	"sync/atomic"
	"unsafe"
)

var (
	// held while the node starts, which takes a while
	starting sync.Mutex
	own      atomic.Pointer[Node]
	// the interface that led outside last, and held while the node is told: two changes may come at once, and the last one counts
	outside atomic.Pointer[string]
	moving  sync.Mutex
)

// started waits for the node, for whoever must not be lost if he comes too early.
func started() *Node {
	starting.Lock()
	defer starting.Unlock()
	return own.Load()
}

// tailnet_start joins the owner's network with what is kept in dir. Both callbacks come from any thread for as long as the process lives;
// what they are given is gone when they return.
//
//export tailnet_start
func tailnet_start(dir, hostname *C.char, in C.tailnet_packet, tell C.tailnet_told, context unsafe.Pointer) {
	place, name := C.GoString(dir), C.GoString(hostname)
	say := func(line string) {
		text := C.CString(line)
		defer C.free(unsafe.Pointer(text))
		C.tailnet_say(tell, text, context)
	}
	pass := func(packet []byte) {
		if len(packet) > 0 {
			C.tailnet_pass(in, unsafe.Pointer(&packet[0]), C.size_t(len(packet)), context)
		}
	}
	starting.Lock()
	go func() {
		defer starting.Unlock()
		if own.Load() != nil {
			return
		}
		node, err := Start(place, name, "", pass, say)
		if err != nil {
			line, _ := json.Marshal(Told{Failed: err.Error()})
			say(string(line))
			return
		}
		own.Store(node)
	}()
}

// tailnet_out takes a packet that iOS wants to send. It never waits: the way into the phone goes through the same hands.
//
//export tailnet_out
func tailnet_out(packet unsafe.Pointer, length C.size_t) {
	if node := own.Load(); node != nil {
		node.Out(unsafe.Slice((*byte)(packet), int(length)))
	}
}

// tailnet_moved tells the name of the interface that leads outside now.
//
//export tailnet_moved
func tailnet_moved(name *C.char) {
	text := C.GoString(name)
	outside.Store(&text)
	go func() {
		if node := started(); node != nil {
			moving.Lock()
			defer moving.Unlock()
			node.Moved(*outside.Load())
		}
	}()
}

//export tailnet_login
func tailnet_login() {
	go func() {
		if node := started(); node != nil {
			node.Login()
		}
	}()
}

func main() {}
