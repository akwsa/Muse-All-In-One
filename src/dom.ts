// Pembantu kecil untuk membuat elemen. Semua teks masuk lewat textContent.

type Child = Node | string | null | false | undefined;

export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Partial<HTMLElementTagNameMap[K]> = {},
  ...children: Child[]
): HTMLElementTagNameMap[K] {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children.filter((c): c is Node | string => !!c));
  return node;
}

export const byId = <T extends HTMLElement = HTMLElement>(id: string) =>
  document.getElementById(id) as T;

// Ikon buatan sendiri: garis 1,5px pada bidang 20px.
const PATHS = {
  account: "M10 9.5a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM4 16.5c.7-3 3-4.5 6-4.500s5.3 1.5 6 4.500",
  plus: "M10 4v12M4 10h12",
  dots: "M5 10h.01M10 10h.01M15 10h.01",
  reload: "M16 10a6 6 0 1 1-1.8-4.3M16 3.500v3.500h-3.500",
  warning: "M10 3.5 17.5 16.5h-15zM10 8.500v3.500M10 14.200v.01",
  moon: "M15.500 12.500A6 6 0 0 1 7.500 4.500a6 6 0 1 0 8 8z",
  projects: "M3.500 4.500h13v11h-13zM3.500 8h13M8.500 8v7.500",
  settings: "M3.500 6h7M14.500 6h2M3.500 14h2M9.500 14h7M12.500 4v4M7.500 12v4",
  folderPlus: "M3 5h5l1.500 2H17v8.500H3zM10 9.500v4M8 11.500h4",
  search: "M9 14a5 5 0 1 0 0-10 5 5 0 0 0 0 10zM13 13l3.500 3.500",
  chevron: "M7.500 5l5 5-5 5",
  inbox: "M3.500 11.500 5.500 4.500h9l2 7v4h-13zM3.500 11.500H7.500q0 2.500 2.500 2.500t2.500-2.500h4",
  bolt: "M11 2.500 4.500 11.500H9l-.500 6L15.500 8H11z",
  back: "M12.500 5l-5 5 5 5",
  shield: "M10 3l6 2.200v4.300c0 3.700-2.500 6.200-6 7.500-3.500-1.300-6-3.800-6-7.500V5.200z",
};

export function icon(name: keyof typeof PATHS): SVGSVGElement {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 20 20");
  svg.setAttribute("aria-hidden", "true");
  svg.classList.add("icon", `icon-${name}`);
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", PATHS[name]);
  svg.append(path);
  return svg;
}
