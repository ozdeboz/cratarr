// The pictures of a place that gives way (APP-7): they take the same few connections the asks do.
import { letGo } from '../core/letGo';

/** The pictures under `root` not in yet, let go of: their address taken off, the worker told. Returned: what gives those still
 *  there their address back. */
export function letGoOfPictures(root: ParentNode): () => void {
  const late = [...root.querySelectorAll<HTMLImageElement>('img[src]')].filter((img) => !img.complete);
  const were = late.map((img) => ({ img, src: img.getAttribute('src')! }));
  for (const { img } of were) img.removeAttribute('src');
  letGo(were.map(({ src }) => src));
  return () => {
    for (const { img, src } of were) if (img.isConnected && !img.hasAttribute('src')) img.setAttribute('src', src);
  };
}
