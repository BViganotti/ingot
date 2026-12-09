# Numerics and tolerances

## Floating point

All coordinates are `f64`. The kernel does not use `f32` for geometry; the STL
exporter converts to `f32` only at the file boundary, as required by the format.

## Tolerances

`Tolerance` carries an absolute linear tolerance (millimetres by convention)
and an angular tolerance (radians). The default linear tolerance is `1e-6` and
the default angular tolerance is `1e-9`.

Tolerances are not global mutable state. They are passed through options and
recorded in reports. Zero, NaN, and infinite tolerances are rejected.

## Robust predicates

`orient2d` and `orient3d` return the exact sign of the determinant of the given
`f64` inputs:

1. Evaluate the determinant and a conservative forward error bound.
2. If the sign is certified, return it.
3. Otherwise convert each coordinate to an exact dyadic integer multiple of a
   common power of two, and evaluate the determinant with a small arbitrary
   precision sign-magnitude integer.

This means the predicate is exact for finite input, not merely "robust enough".
An exponent spread larger than 4096 bits is refused with a typed error rather
than allocating without bound. Non-finite input is refused.

## Weld tolerance

STL has no shared vertex indices, so importers weld positions within `1e-9`.
The weld uses a deterministic spatial hash aligned to the origin. The operation
is idempotent: welding an already welded mesh merges zero vertices.

## Boolean epsilon

Boolean splits use `epsilon * diagonal`, with `epsilon = 1e-7` by default and a
floor of `1e-12`. The same epsilon drives polygon classification, T-junction
repair, and output welding. Increasing the epsilon helps near-coplanar input but
can collapse genuinely thin features, so the default is conservative.

## Thickness sampling

Thickness is reported with:

- sampling method: area-stratified face samples;
- multi-ray cone half angle;
- ray count per sample;
- linear tolerance.

The thickness result includes the method string and the tolerance. Values are
only produced for closed, outward-oriented meshes. Open input returns
`ThicknessError::NotWatertight`.

## Failure policy

Unsupported or ambiguous geometry produces a typed error. The kernel does not
silently approximate an unsupported case and does not report a watertight mesh
that failed the independent incidence check.
