package consumer

import lib "example.com/ripplemap/library"

/*
Observe records an aliased package reference after a non-ASCII prefix on the same line.
*/
func Observe() int {
	return len("🚀") + lib.Removed(2) + lib.Retained(3) + Removed(4)
}

/*
Removed is unrelated to the identically named library export.
*/
func Removed(value int) int {
	return value + 10
}
