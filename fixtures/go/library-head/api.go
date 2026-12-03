package library

/*
Retained keeps the same supported public signature after an internal move and rename.
*/
func Retained(value int) int {
	return newScale(value)
}

/*
newScale replaces the private implementation helper.
*/
func newScale(value int) int {
	return value * 2
}
