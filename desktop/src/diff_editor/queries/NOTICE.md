Vendored tree-sitter highlight queries used to fill empty `highlights` strings
in gpui-component 0.5.1 (`tree-sitter-languages`).

| Language | Crate | Version | Source file | License |
| --- | --- | --- | --- | --- |
| Swift | tree-sitter-swift | 0.7.6 | queries/highlights.scm | MIT (`swift/LICENSE`) |
| C# | tree-sitter-c-sharp | 0.23.5 | queries/highlights.scm | MIT (`csharp/LICENSE`) |
| CMake | tree-sitter-cmake | 0.7.7 | queries/highlights.scm | MIT (`cmake/LICENSE`) |

The `.scm` files are copied verbatim from those crate versions. Capture names
are remapped at registration onto the HighlightTheme names used by
gpui-component.
