export const themes = [
  {
    id: "auto",
    name: "По обложке",
    surface: "17,21,33",
    accent: "190,176,236",
    muted: "#b1bbcf",
  },
  {
    id: "midnight",
    name: "Полночь",
    surface: "14,22,55",
    accent: "154,181,255",
    muted: "#acbce8",
  },
  {
    id: "ocean",
    name: "Лагуна",
    surface: "5,41,53",
    accent: "100,227,240",
    muted: "#a2cbd8",
  },
  {
    id: "forest",
    name: "Хвоя",
    surface: "12,43,35",
    accent: "134,233,181",
    muted: "#a4ccbc",
  },
  {
    id: "plum",
    name: "Сирень",
    surface: "43,26,64",
    accent: "210,169,255",
    muted: "#c6b6df",
  },
  {
    id: "rose",
    name: "Пион",
    surface: "59,25,45",
    accent: "255,161,201",
    muted: "#e0b0c9",
  },
  {
    id: "sunset",
    name: "Закат",
    surface: "62,29,26",
    accent: "255,167,119",
    muted: "#e8baa7",
  },
  {
    id: "coffee",
    name: "Карамель",
    surface: "49,36,23",
    accent: "245,198,134",
    muted: "#d7c3ab",
  },
  {
    id: "graphite",
    name: "Графит",
    surface: "39,41,47",
    accent: "205,219,241",
    muted: "#bec4d0",
  },
  {
    id: "ink",
    name: "Тушь",
    surface: "3,4,6",
    accent: "238,239,243",
    muted: "#bdbdc6",
  },
];
export function themeById(id?: string) {
  return themes.find((theme) => theme.id === id) ?? themes[0];
}
