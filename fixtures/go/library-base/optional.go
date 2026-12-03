//go:build ripple_extra

package library

/*
Tagged exists only in the explicitly enabled alternate build configuration.
*/
func Tagged() int {
	return 1
}
