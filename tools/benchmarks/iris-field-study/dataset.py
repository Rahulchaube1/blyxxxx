"""Derive the numerical inputs and a held-out prediction export from the CC BY Iris data."""
import csv
import hashlib
import math
from pathlib import Path


HERE = Path(__file__).resolve().parent
FILE = HERE / "bezdekIris.data"
SHA256 = "0fed2a99db77ec533a62dc66894d3ec6df3b58b6a8f3cf4a6b47e4086b7f97dc"
FEATURES = ["sepal_length_cm", "sepal_width_cm", "petal_length_cm", "petal_width_cm"]


def rows():
    if hashlib.sha256(FILE.read_bytes()).hexdigest() != SHA256:
        raise ValueError("Unexpected UCI data digest")
    with FILE.open(newline="", encoding="ascii") as stream:
        records = [row for row in csv.reader(stream) if row]
    assert len(records) == 150 and all(len(row) == 5 for row in records)
    return records


def write_csv(path, columns, items):
    with path.open("w", newline="", encoding="utf-8") as stream:
        writer = csv.writer(stream, lineterminator="\n")
        writer.writerow(columns)
        writer.writerows(items)


def fixtures(directory):
    directory.mkdir(parents=True, exist_ok=True)
    source = rows()
    write_csv(directory/"iris-readings.csv", [*FEATURES, "species"], source)
    dataset = [(i+1, [float(x) for x in row[:4]], int(row[4] == "Iris-virginica"))
               for i, row in enumerate(source)]
    train = [record for record in dataset if (record[0]-1) % 5 != 0]
    test = [record for record in dataset if (record[0]-1) % 5 == 0]
    means = [math.fsum(r[1][j] for r in train)/len(train) for j in range(4)]
    sd = [math.sqrt(math.fsum((r[1][j]-means[j])**2 for r in train)/len(train)) for j in range(4)]
    def standardize(x):
        return [1.0]+[(v-m)/s for v,m,s in zip(x,means,sd)]
    def probability(weights, x):
        return 1/(1+math.exp(-math.fsum(w*v for w,v in zip(weights,x))))
    weights = [0.0]*5
    inputs = [(standardize(x), y) for _,x,y in train]
    for _ in range(400):
        errors = [probability(weights,x)-y for x,y in inputs]
        gradients = [math.fsum(e*x[j] for e,(x,_) in zip(errors,inputs))/len(train)
                     for j in range(5)]
        weights = [w-0.4*(g+(0.01*w if j else 0)) for j,(w,g) in enumerate(zip(weights,gradients))]
    write_csv(directory/"iris-predictions.csv", ["row_id","actual","probability"],
              [(i,y,format(probability(weights,standardize(x)),".12f")) for i,x,y in test])


if __name__ == "__main__":
    import argparse
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("output",type=Path)
    fixtures(cli.parse_args().output)
