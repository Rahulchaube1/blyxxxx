# Blyx CSV field tools

Both programs accept a UTF-8 CSV file from your machine and write one CSV result to standard output. Extract the tools, then run from the directory containing your data.

```sh
./telemetry iris-readings.csv sepal_length_cm 6
./model-score iris-predictions.csv actual probability 0.5
```

On Windows use `.\telemetry.exe` and `.\model-score.exe`. The precompiled programs were built and tested with the publicly released Blyx 0.6.0 driver and the native Rust backend. Each executable runs without a Blyx or Rust installation. Rebuilding the source requires the Blyx compiler, a Rust toolchain and a system linker.

```sh
blyxc build telemetry.blyx --backend rustc -o telemetry
blyxc build model-score.blyx --backend rustc -o model-score
```

## Summarise a numerical column

`telemetry FILE COLUMN THRESHOLD` locates the column by header, reports observed and missing values, counts readings greater than or equal to the threshold and calculates the minimum, mean and maximum. It updates the mean as it encounters each value. The included Iris file has 150 observed sepal lengths, 67 at or above 6 cm, a minimum of 4.3, a mean of approximately 5.8433 and a maximum of 7.9 cm.

## Evaluate a model export

`model-score FILE LABEL PROBABILITY THRESHOLD` accepts observed binary labels (0 or 1) and predicted probabilities from any model. A probability equal to the threshold predicts the positive class. The result includes the four confusion counts, accuracy, precision, recall and Brier score (mean squared probability error). Precision or recall has an empty field when its denominator is zero. Probabilities or thresholds outside [0,1] fail validation. Running the example at 0.5 gives 10 true positives, 19 true negatives, one false positive and no false negatives.

Both tools recognise a header, LF or CRLF line endings, empty lines, quoted commas and doubled quotation marks. Each CSV record occupies one physical line. Scorecard rows require both values. The telemetry tool skips empty selected fields and rejects nonempty invalid numbers. Incorrect row widths, ambiguous headers and invalid values produce a line-numbered error and exit status 2. Read errors exit with status 4. The current native host reads the file into memory. Choose input sizes that fit available RAM.

## Where the examples come from

R. A. Fisher's Iris measurements are distributed by the UCI Machine Learning Repository under CC BY 4.0. The readings file adds column headings. The predictions file holds out every fifth observation for scoring a simple logistic classifier of *Iris virginica* against the other two species. The remaining 120 rows fit the model. The trained model itself is unnecessary for scoring an exported probability file. [Iris source](https://archive.ics.uci.edu/dataset/53/iris) · [Data license](https://creativecommons.org/licenses/by/4.0/)

The two Blyx implementations and shared CSV parser use the language repository's MIT or Apache-2.0 license.
