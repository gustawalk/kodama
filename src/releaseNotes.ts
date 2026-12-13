import v170 from "../docs/releases/v1.7.0.md?raw";
import v160 from "../docs/releases/v1.6.0.md?raw";
import v153 from "../docs/releases/v1.5.3.md?raw";
import v152 from "../docs/releases/v1.5.2.md?raw";
import v151 from "../docs/releases/v1.5.1.md?raw";
import v150 from "../docs/releases/v1.5.0.md?raw";
import v140 from "../docs/releases/v1.4.0.md?raw";
import v131 from "../docs/releases/v1.3.1.md?raw";
import v130 from "../docs/releases/v1.3.0.md?raw";
import v120 from "../docs/releases/v1.2.0.md?raw";
import v110 from "../docs/releases/v1.1.0.md?raw";
import v100 from "../docs/releases/v1.0.0.md?raw";
import v010 from "../docs/releases/v0.1.0.md?raw";

const parseNotes = (source: string) => {
  const lines = source.trim().split(/\r?\n/);
  return {
    version: lines[0].replace(/^# Kodama /, ""),
    changes: lines.filter((line) => line.startsWith("- ")).map((line) => line.slice(2)),
  };
};

export const releaseNotes = [
  v170,
  v160,
  v153,
  v152,
  v151,
  v150,
  v140,
  v131,
  v130,
  v120,
  v110,
  v100,
  v010,
].map(parseNotes);
