import { describe, expect, it } from "vitest";
import { fmt, parseDate, parsePaise, parseRate, drcr, fyEnd, parseQty, fmtQty, lineAmount, parseMinor, showMinor, toBasePaise } from "./format";

describe("money", () => {
  it("parses exactly", () => {
    expect(parsePaise("1,23,456.5")).toBe(12345650);
    expect(parsePaise("0.1")).toBe(10);
    expect(parsePaise("-25")).toBe(-2500);
    expect(parsePaise("1.234")).toBeNull();
    expect(parsePaise("abc")).toBeNull();
    expect(parsePaise(".")).toBeNull();
  });
  it("formats with Indian grouping", () => {
    expect(fmt(123456789)).toBe("12,34,567.89");
    expect(fmt(-5)).toBe("-0.05");
    expect(drcr(-100000)).toBe("1,000.00 Cr");
  });
  it("rates", () => {
    expect(parseRate("18")).toBe(1800);
    expect(parseRate("2.5")).toBe(250);
    expect(parseRate("101")).toBeNull();
  });
});

describe("dates", () => {
  it("accepts accountant formats", () => {
    expect(parseDate("1-4-24")).toBe("2024-04-01");
    expect(parseDate("01/04/2024")).toBe("2024-04-01");
    expect(parseDate("1-Apr-2024")).toBe("2024-04-01");
    expect(parseDate("15", "2024-06-03")).toBe("2024-06-15");
    expect(parseDate("31-2-24")).toBeNull();
    expect(fyEnd("2024-04-01")).toBe("2025-03-31");
  });
});

describe("quantities", () => {
  it("parses, formats and values like the engine", () => {
    expect(parseQty("12.5")).toBe(12500);
    expect(parseQty("0.001")).toBe(1);
    expect(parseQty("1.0001")).toBeNull();
    expect(fmtQty(12500, "Kg")).toBe("12.5 Kg");
    expect(fmtQty(5000, "", 2)).toBe("5.00");
    expect(lineAmount(2500, 10050)).toBe(25125);
    expect(lineAmount(1, 1000)).toBe(1);
  });
});

describe("foreign currency maths (must match the Rust engine)", () => {
  it("converts and rounds half away from zero", () => {
    expect(toBasePaise(10000, 834521, 2)).toBe(834521);
    expect(toBasePaise(-10000, 834521, 2)).toBe(-834521);
    expect(toBasePaise(1, 835000, 2)).toBe(84);
    expect(toBasePaise(1, 834999, 2)).toBe(83);
    expect(toBasePaise(1000, 5000, 0)).toBe(50000);
  });
  it("parses minor units strictly", () => {
    expect(parseMinor("12.5", 2)).toBe(1250);
    expect(parseMinor("83.4521", 4)).toBe(834521);
    expect(parseMinor("12.345", 2)).toBeNull();
    expect(parseMinor("1,000", 0)).toBe(1000);
    expect(showMinor(1250, 2)).toBe("12.50");
    expect(showMinor(-5, 3)).toBe("-0.005");
  });
});
