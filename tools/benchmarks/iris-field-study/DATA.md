# Data source and attribution

R. A. Fisher, *Iris*, UCI Machine Learning Repository. The 150 rows record four flower measurements in centimetres, with 50 observations in each of three species. UCI distributes the data under the Creative Commons Attribution 4.0 International license. [UCI record](https://archive.ics.uci.edu/dataset/53/iris) · [DOI](https://doi.org/10.24432/C56C76) · [License](https://creativecommons.org/licenses/by/4.0/)

`bezdekIris.data` is the unchanged member of UCI's publicly downloadable `iris.zip`. Its SHA-256 is `0fed2a99db77ec533a62dc66894d3ec6df3b58b6a8f3cf4a6b47e4086b7f97dc`. [Original archive](https://archive.ics.uci.edu/static/public/53/iris.zip)

The telemetry fixture adds a header to those records. The benchmark selects columns one and three, preserving file order. The scorecard fixture contains predictions from a binary logistic model for *Iris virginica*. The 30 held-out rows have zero-based file positions divisible by five. The other 120 rows determine the feature means, scales and weights. The model uses four standardised features, a free intercept, 400 full-batch gradient updates, a step of 0.4 and an L2 coefficient of 0.01 on the feature weights. The exported probabilities are rounded to 12 decimal places. The split retains all three classes in both sets. These files demonstrate an evaluation workflow on a small historical dataset.
