import { describe, expect, it } from "vitest";
import { placeContextMenu } from "./menuPosition";

describe("placeContextMenu", () => {
  const menu = { width: 240, height: 360 };
  const viewport = { width: 1180, height: 760 };

  it("anchors the menu to the right edge of the more button", () => {
    const position = placeContextMenu(
      {
        type: "element",
        rect: { left: 820, right: 860, top: 220, bottom: 254 },
      },
      menu,
      viewport,
    );
    expect(position).toEqual({ left: 620, top: 260 });
  });

  it("opens above a button near the bottom viewport edge", () => {
    const position = placeContextMenu(
      {
        type: "element",
        rect: { left: 1090, right: 1130, top: 610, bottom: 646 },
      },
      menu,
      viewport,
    );
    expect(position).toEqual({ left: 890, top: 244 });
  });

  it("keeps right-click menus inside the viewport", () => {
    const position = placeContextMenu(
      { type: "point", x: 1160, y: 730 },
      menu,
      viewport,
    );
    expect(position).toEqual({ left: 920, top: 370 });
  });
});
