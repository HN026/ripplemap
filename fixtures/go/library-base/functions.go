package library

/*
Removed is the public function removed by the candidate release.
*/
func Removed(value int) int {
	return oldScale(value)
}

/*
Retained keeps its public binding while its implementation moves and changes names.
*/
func Retained(value int) int {
	return oldScale(value)
}

/*
oldScale is an internal implementation detail.
*/
func oldScale(value int) int {
	return value * 2
}
