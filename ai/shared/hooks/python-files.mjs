/** Resolve edited Python files without permitting paths outside the working directory. */
import { editedFiles } from './edited-files.mjs';

export function editedPythonFiles(event) {
  return editedFiles(event, path => /\.pyi?$/i.test(path));
}
