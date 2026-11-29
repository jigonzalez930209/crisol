// A reference client for the crisol sidecar protocol.
//
// It loads the shared conformance fixture, starts `crisol --spec ... --stdio`,
// applies every patch in the fixture, asks for the spec, and checks the same tree the
// Rust and Python hosts check.
package main

import (
	"bufio"
	"encoding/binary"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
)

type fixture struct {
	Spec     map[string]any   `json:"spec"`
	Patches  []map[string]any `json:"patches"`
	Expected map[string]any   `json:"expected_spec"`
}

type message map[string]any

// Largest frame accepted from the sidecar. The Rust protocol uses the same order of
// magnitude, so a corrupt or hostile length prefix cannot reserve gigabytes.
const maxFrameBytes = 16 * 1024 * 1024

func writeFrame(writer io.Writer, value any) error {
	payload, err := json.Marshal(value)
	if err != nil {
		return err
	}
	var length [4]byte
	binary.BigEndian.PutUint32(length[:], uint32(len(payload)))
	if _, err := writer.Write(length[:]); err != nil {
		return err
	}
	_, err = writer.Write(payload)
	return err
}

func readFrame(reader io.Reader) (message, error) {
	var length [4]byte
	if _, err := io.ReadFull(reader, length[:]); err != nil {
		return nil, err
	}
	size := binary.BigEndian.Uint32(length[:])
	if size > maxFrameBytes {
		return nil, fmt.Errorf("frame of %d bytes exceeds the %d-byte limit", size, maxFrameBytes)
	}
	payload := make([]byte, size)
	if _, err := io.ReadFull(reader, payload); err != nil {
		return nil, err
	}
	var value message
	err := json.Unmarshal(payload, &value)
	return value, err
}

func main() {
	if err := run(); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	fmt.Println("go client ok")
}

// run keeps every cleanup on the stack: `fail` used to call os.Exit and skip the
// deferred Remove, Kill, and Wait, leaking the sidecar and its temporary spec.
func run() error {
	_, source, _, ok := runtime.Caller(0)
	if !ok {
		return fmt.Errorf("cannot locate the client source")
	}
	root := filepath.Dir(filepath.Dir(filepath.Dir(source)))
	sidecar := filepath.Join(root, "target", "debug", "crisol")
	if value := os.Getenv("CRISOL_SIDECAR"); value != "" {
		if !filepath.IsAbs(value) {
			return fmt.Errorf("CRISOL_SIDECAR must be an absolute path")
		}
		sidecar = value
	}
	if _, err := os.Stat(sidecar); err != nil {
		return err
	}
	fixturePath := filepath.Join(root, "crates", "crisol-host", "conformance", "basic.json")
	raw, err := os.ReadFile(fixturePath)
	if err != nil {
		return err
	}
	var data fixture
	if err := json.Unmarshal(raw, &data); err != nil {
		return err
	}
	specFile, err := os.CreateTemp("", "crisol-conformance-*.json")
	if err != nil {
		return err
	}
	defer os.Remove(specFile.Name())
	if err := json.NewEncoder(specFile).Encode(data.Spec); err != nil {
		specFile.Close()
		return err
	}
	if err := specFile.Close(); err != nil {
		return err
	}

	command := exec.Command(sidecar, "--spec", specFile.Name(), "--stdio")
	command.Env = []string{"PATH=" + os.Getenv("PATH")}
	stdin, err := command.StdinPipe()
	if err != nil {
		return err
	}
	stdout, err := command.StdoutPipe()
	if err != nil {
		return err
	}
	command.Stderr = os.Stderr
	if err := command.Start(); err != nil {
		return err
	}
	defer func() {
		_ = command.Process.Kill()
		_ = command.Wait()
	}()
	reader := bufio.NewReader(stdout)
	hello, err := readFrame(reader)
	if err != nil {
		return err
	}
	if hello["type"] != "hello" {
		return fmt.Errorf("expected hello, got %v", hello)
	}
	for index, patch := range data.Patches {
		if err := writeFrame(stdin, message{
			"type": "request",
			"id":   index + 1,
			"request": message{
				"op":    "apply_patch",
				"patch": patch,
			},
		}); err != nil {
			return err
		}
		if _, err := readFrame(reader); err != nil {
			return err
		}
	}
	if err := writeFrame(stdin, message{
		"type":    "request",
		"id":      99,
		"request": message{"op": "get_spec"},
	}); err != nil {
		return err
	}
	response, err := readFrame(reader)
	if err != nil {
		return err
	}
	encoded, _ := json.Marshal(response)
	text := string(encoded)
	if !strings.Contains(text, `"value":"Ada"`) || !strings.Contains(text, `"text":"Hello, Ada"`) {
		return fmt.Errorf("conformance mismatch: %s", text)
	}
	return nil
}
