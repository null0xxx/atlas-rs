module.exports = { five(): number { return 5; }, tax(): number { return 1; }, total(): number { return this.tax() + 4; } };
