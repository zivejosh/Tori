// Fails when the page's JavaScript grows past its budget.
import { readdirSync, statSync } from "node:fs";

const BUDGET = 150_000;
const files = readdirSync("dist", { recursive: true }).filter((f) => f.endsWith(".js"));
const total = files.reduce((sum, f) => sum + statSync(`dist/${f}`).size, 0);
console.log(`${total} bytes of JavaScript; the budget is ${BUDGET}`);
if (files.length === 0 || total > BUDGET) process.exit(1);
