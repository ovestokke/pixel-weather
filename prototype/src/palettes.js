// Each state is a complete, intentionally chosen palette. No runtime alpha tinting.
const clearDay = {
  skyTop:"#3c879c", skyMid:"#79b5b2", skyLow:"#c5d6b7", horizon:"#e7ddb0",
  far:"#789b98", farShade:"#547b7c", rock:"#385f65", rockShade:"#294a55", snow:"#d5dfc5",
  water:"#3c7f86", waterDeep:"#2b6572", waterLight:"#83b8aa", foam:"#d2ddba",
  shore:"#294b46", pine:"#193a3c", pineLight:"#3e6655",
  cabin:"#ad5540", cabinLight:"#d07b51", roof:"#593e3c", trim:"#f0ddb0", window:"#6d9da1",
  cloud:"#e8e5c8", cloudShade:"#b9cbbd", rain:"#d8e4d2",
  ui:"#122f3b", uiRaised:"#1d4350", ink:"#fff0c9", muted:"#a8c2b5", accent:"#f3c66d", rainBar:"#78aaa9",
};

const overcastDay = {
  skyTop:"#718b94", skyMid:"#98aaa9", skyLow:"#bdc6b8", horizon:"#c9cdbd",
  far:"#829694", farShade:"#687f80", rock:"#4d696d", rockShade:"#3b575f", snow:"#c7d0c3",
  water:"#5c8083", waterDeep:"#456b73", waterLight:"#9bb5aa", foam:"#c8d2bd",
  shore:"#38534f", pine:"#263f43", pineLight:"#536e60",
  cabin:"#a45b49", cabinLight:"#c47b5c", roof:"#534449", trim:"#e8dfc5", window:"#90a9a8",
  cloud:"#b7c2b9", cloudShade:"#879b9c", rain:"#d9e4d9",
  ui:"#1b3440", uiRaised:"#294955", ink:"#fff2d5", muted:"#b7cbc2", accent:"#eed59a", rainBar:"#9dbdb7",
};

const clearTwilight = {
  skyTop:"#3e4b67", skyMid:"#98666b", skyLow:"#d68b70", horizon:"#e7af79",
  far:"#776878", farShade:"#5a536a", rock:"#3d4359", rockShade:"#30364e", snow:"#bca7a0",
  water:"#625f73", waterDeep:"#454b63", waterLight:"#b17c73", foam:"#dfaa7b",
  shore:"#343d4a", pine:"#242f3e", pineLight:"#4e5660",
  cabin:"#9d5148", cabinLight:"#c07155", roof:"#493640", trim:"#e5c7a0", window:"#ffd88c",
  cloud:"#b38b89", cloudShade:"#756477", rain:"#aab0bd",
  ui:"#242b40", uiRaised:"#343c52", ink:"#ffedc9", muted:"#c0acb0", accent:"#efb877", rainBar:"#8f879a",
};

const rainTwilight = {
  ...clearTwilight,
  cloud:"#887783", cloudShade:"#5f596e", rain:"#b2a6b0",
};

const clearNight = {
  skyTop:"#111a30", skyMid:"#1d2e47", skyLow:"#33465a", horizon:"#3c5060",
  far:"#304457", farShade:"#27394e", rock:"#203247", rockShade:"#18283b", snow:"#718699",
  water:"#1c354b", waterDeep:"#142a40", waterLight:"#426276", foam:"#8ba0a8",
  shore:"#1d3039", pine:"#12252f", pineLight:"#2c4750",
  cabin:"#684744", cabinLight:"#77565d", roof:"#302c39", trim:"#b7b5a4", window:"#ffd783",
  cloud:"#35475b", cloudShade:"#27394d", rain:"#718da2",
  ui:"#0d1929", uiRaised:"#192b3e", ink:"#f5e9ca", muted:"#9eafbc", accent:"#dfc58f", rainBar:"#5f7f96",
};

const rainNight = {
  ...clearNight,
  skyTop:"#121b2c", skyMid:"#233247", skyLow:"#304154", horizon:"#37495a",
  far:"#2c3d50", rock:"#213144", water:"#1b3145", waterLight:"#3d596e",
  cloud:"#2b3b4e", cloudShade:"#202f42", rain:"#7893a8",
  cabin:"#5f4145", cabinLight:"#6f5159",
  ui:"#0c1726", uiRaised:"#18293b", ink:"#f7ebcd", muted:"#a5b5c0", accent:"#e4ca94", rainBar:"#68879d",
};

export const PALETTES = { clearDay, overcastDay, clearTwilight, rainTwilight, clearNight, rainNight };

export function paletteFor(hour) {
  const wet = hour.precipitation > 0 || hour.cloudCover >= 0.75;
  const elevation = Number(hour.solarElevation) || 0;
  if (!hour.polarNight && elevation >= 0) return wet ? overcastDay : clearDay;
  if (elevation >= -6) return wet ? rainTwilight : clearTwilight;
  return wet ? rainNight : clearNight;
}

export function relativeLuminance(hex) {
  const channels = hex.match(/[a-f\d]{2}/gi).map(v => parseInt(v, 16) / 255).map(v => v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
  return channels[0] * 0.2126 + channels[1] * 0.7152 + channels[2] * 0.0722;
}

export function contrastRatio(a, b) {
  const [hi, lo] = [relativeLuminance(a), relativeLuminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}
