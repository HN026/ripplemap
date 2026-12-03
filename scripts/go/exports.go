// This manual feasibility helper is not a production Ripplemap adapter.
package main

import (
	"encoding/json"
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"go/types"
	"os"
	"os/exec"
	"path/filepath"
)

type packageFiles struct {
	Dir        string
	ImportPath string
	GoFiles    []string
	CgoFiles   []string
}

type export struct {
	Name      string `json:"name"`
	Path      string `json:"path"`
	Line      int    `json:"line"`
	Column    int    `json:"column"`
	EndColumn int    `json:"end_column"`
	Signature string `json:"signature"`
}

/*
main extracts supported root functions using the Go compiler's type checker.
*/
func main() {
	if err := run(); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

/*
run reads the build-selected files and rejects unsupported extraction inputs.
*/
func run() error {
	command := exec.Command("go", "list", "-json", ".")
	bytes, err := command.Output()
	if err != nil {
		return fmt.Errorf("list selected package: %w", err)
	}
	var input packageFiles
	if err := json.Unmarshal(bytes, &input); err != nil {
		return err
	}
	if len(input.CgoFiles) != 0 {
		return fmt.Errorf("cgo extraction is unsupported")
	}
	fset := token.NewFileSet()
	var files []*ast.File
	for _, name := range input.GoFiles {
		file, err := parser.ParseFile(fset, filepath.Join(input.Dir, name), nil, 0)
		if err != nil {
			return err
		}
		for _, declaration := range file.Decls {
			if function, ok := declaration.(*ast.FuncDecl); ok && function.Recv != nil {
				return fmt.Errorf("method extraction is unsupported")
			}
			if group, ok := declaration.(*ast.GenDecl); ok && group.Tok == token.TYPE {
				return fmt.Errorf("declared types are unsupported by this feasibility extractor")
			}
		}
		if len(file.Imports) != 0 {
			return fmt.Errorf("this feasibility extractor supports import-free root packages only")
		}
		files = append(files, file)
	}
	checked, err := new(types.Config).Check(input.ImportPath, fset, files, nil)
	if err != nil {
		return err
	}
	result := []export{}
	for _, name := range checked.Scope().Names() {
		object := checked.Scope().Lookup(name)
		if !object.Exported() {
			continue
		}
		function, ok := object.(*types.Func)
		if !ok {
			return fmt.Errorf("unsupported public construct %s", object.Name())
		}
		signature := function.Type().(*types.Signature)
		if signature.Recv() != nil || signature.TypeParams().Len() != 0 {
			return fmt.Errorf("methods and generic functions are unsupported")
		}
		position := fset.PositionFor(function.Pos(), false)
		result = append(result, export{
			Name: name, Path: filepath.Base(position.Filename), Line: position.Line,
			Column: position.Column, EndColumn: position.Column + len(name),
			Signature: types.TypeString(signature, nil),
		})
	}
	return json.NewEncoder(os.Stdout).Encode(result)
}
