export interface MenuRect {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

export type MenuAnchor =
  | { type: "element"; rect: MenuRect }
  | { type: "point"; x: number; y: number };

export interface MenuSize {
  width: number;
  height: number;
}

export interface ViewportSize {
  width: number;
  height: number;
}

export interface MenuPosition {
  left: number;
  top: number;
}

interface PlacementOptions {
  margin?: number;
  gap?: number;
}

export function placeContextMenu(
  anchor: MenuAnchor,
  menu: MenuSize,
  viewport: ViewportSize,
  options: PlacementOptions = {},
): MenuPosition {
  const margin = options.margin ?? 10;
  const gap = options.gap ?? 6;
  const maxLeft = Math.max(margin, viewport.width - menu.width - margin);
  const maxTop = Math.max(margin, viewport.height - menu.height - margin);
  const clamp = (value: number, max: number) =>
    Math.max(margin, Math.min(value, max));

  if (anchor.type === "point") {
    const preferredLeft =
      anchor.x + menu.width + margin <= viewport.width
        ? anchor.x
        : anchor.x - menu.width;
    const preferredTop =
      anchor.y + menu.height + margin <= viewport.height
        ? anchor.y
        : anchor.y - menu.height;
    return {
      left: clamp(preferredLeft, maxLeft),
      top: clamp(preferredTop, maxTop),
    };
  }

  const { rect } = anchor;
  const preferredLeft = rect.right - menu.width;
  const below = rect.bottom + gap;
  const above = rect.top - menu.height - gap;
  const preferredTop =
    below + menu.height <= viewport.height - margin
      ? below
      : above >= margin
        ? above
        : rect.bottom + gap;

  return {
    left: clamp(preferredLeft, maxLeft),
    top: clamp(preferredTop, maxTop),
  };
}
