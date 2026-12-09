# Batch CLI

The binary starts the Studio by default and also provides deterministic batch
commands. It never prompts interactively.

```sh
ingot                          # same as: ingot studio
ingot studio [--no-open] [--port N]
ingot analyze <file> [--json out] [--pull x,y,z] [--min-wall mm]
               [--min-draft deg] [--tool radius]
ingot info <file>
ingot export <file> --format stl|obj --out <file>
ingot cam <file> --out <file.nc> [--op pocket|contour] [--tool radius] [--step mm]
ingot demo
ingot parts
```

## analyze

Loads STL or OBJ, runs the full DFM pipeline, and prints the JSON report. With
`--json`, the report is written to the file and a short confirmation is printed.
Input must be watertight; an open mesh returns a typed error and exit code 2.

## info

Prints vertex/triangle counts, area, signed volume, watertightness, component
count, and Euler characteristic.

## export

Imports the file and writes binary STL or OBJ. The format defaults to the output
extension.

## cam

Generates a 2.5D pocket or contour toolpath and writes G-code. The command uses
the same kernel as the Studio; it does not have a separate implementation.

## demo

Runs the Studio part library through DFM and prints a one-line summary per part,
then rebuilds a parametric plate with a hole.

## Exit codes

- `0`: success.
- `2`: typed error (parse failure, unsupported geometry, invalid option, I/O).

The CLI is a batch/reporting surface. The product surface is the Studio.
