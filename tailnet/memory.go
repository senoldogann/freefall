package main

/*
#include <stddef.h>
*/
import "C"

import (
	"fmt"
	"runtime"
	"unsafe"
)

// tailnet_memory writes how much of the memory is Go's, for the diary of the tunnel. All goroutines stand still for a moment for it.
//
//export tailnet_memory
func tailnet_memory(text *C.char, length C.size_t) {
	if length == 0 {
		return
	}
	var is runtime.MemStats
	runtime.ReadMemStats(&is)
	waiting := 0
	if node := own.Load(); node != nil {
		waiting = len(node.wire.out)
	}
	line := fmt.Sprintf("Go heap %d live %d idle %d stacks %d other %d MB, %d goroutines, %d packets wait", is.HeapInuse>>20, is.HeapAlloc>>20,
		(is.HeapIdle-is.HeapReleased)>>20, is.StackInuse>>20, (is.GCSys+is.MSpanSys+is.MCacheSys+is.BuckHashSys+is.OtherSys)>>20, runtime.NumGoroutine(), waiting)
	into := unsafe.Slice((*byte)(unsafe.Pointer(text)), int(length))
	into[copy(into[:len(into)-1], line)] = 0
}
