def main():
    previous = jumps = distance = 0
    for _ in range(10000000):
        current = (previous + 37) % 1024
        delta = abs(current - previous)
        if delta > 500:
            jumps += 1
        distance += delta
        previous = current
    print(jumps)
    print(distance)

if __name__ == "__main__":
    main()
