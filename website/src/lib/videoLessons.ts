// The standalone introduction is followed by @Blyx-Lang's lessons in course order.
export const videoLessons = [
    {
        id: "PFGiRk6V7tw", title: "From three readings to a million", topic: "Meet Blyx",
        duration: "10:00", poster: "/blyx-intro.webp", example: "weighted-mean",
        summary: "What’s the average of 5, 7 and 9 if the last reading lasts twice as long? Work it out in the playground, then see how a native Blyx program handles a million rows.",
    },
    {
        id: "LcLmDJUE9To", title: "Your first Blyx program", topic: "First program",
        duration: "1:03", poster: "/lessons/01-first-program.jpg", example: "hello",
        summary: "Print a greeting, then change it to include your name. Add a second line that calculates six times seven and run both lines together.",
    },
    {
        id: "_kW16KVGo-Q", title: "What fits in a row?", topic: "Arithmetic",
        duration: "1:07", poster: "/lessons/02-arithmetic.jpg", example: "arithmetic",
        summary: "You have 23 photos and space for five in each row. Use division to count full rows and the remainder to find how many photos are left.",
    },
    {
        id: "X2plS_gv8W8", title: "Print a receipt", topic: "Printing text",
        duration: "1:03", poster: "/lessons/03-text-output.jpg", example: "text-output",
        summary: "Put a label and a calculated price on the same line, then print “Paid” on the next. See where print! and println! move the cursor.",
    },
    {
        id: "yDlLLOOZAfg", title: "One name, two values", topic: "Variable scope",
        duration: "1:03", poster: "/lessons/04-bindings.jpg", example: "scope",
        summary: "Why does the same name print 8 inside a pair of braces and 3 outside? Follow each binding to see where its value applies.",
    },
    {
        id: "yGsIEi8RsrY", title: "Who gets the boundary?", topic: "Conditions",
        duration: "1:05", poster: "/lessons/05-decisions.jpg", example: "decisions",
        summary: "A weather display calls 30 degrees hot. Change one character so that 30 counts as mild, then test the values on either side.",
    },
    {
        id: "JxqujdwZl70", title: "Turn a calculation into a function", topic: "Functions",
        duration: "1:05", poster: "/lessons/06-functions.jpg", example: "unit-price",
        summary: "Two customers order different quantities at different prices. Write a function that calculates either total, then use it to add up both orders.",
    },
    {
        id: "nfFP0o7PkLY", title: "Find the biggest equal share", topic: "While loops",
        duration: "1:09", poster: "/lessons/07-control-flow.jpg", example: "gcd",
        summary: "How many identical kits can you make from 48 pencils and 18 pens? Follow a while loop that uses remainders to find the greatest common divisor.",
    },
    {
        id: "wr4-ysVWX_g", title: "Find the next multiple", topic: "Loop results",
        duration: "1:05", poster: "/lessons/08-loop-exits.jpg", example: "loop-result",
        summary: "Start just after 9 and find the first multiple of 4. Use continue to skip a number and break to return the first one that fits.",
    },
    {
        id: "byOepkzfz40", title: "When a function calls itself", topic: "Recursion",
        duration: "1:07", poster: "/lessons/09-recursion.jpg", example: "fibonacci",
        summary: "Start with 0 and 1. Each Fibonacci number is the sum of the two before it. Trace the calls to see how the function knows when to stop.",
    },
    {
        id: "7rS98CV1pWc", title: "When an average needs weights", topic: "Weighted means",
        duration: "1:10", poster: "/lessons/10-vectors.jpg", example: "weighted-mean",
        summary: "A sensor spends twice as long at 9 as it does at 5 or 7. Pair the readings with their durations and use a dot product to find the average over time.",
    },
] as const;
