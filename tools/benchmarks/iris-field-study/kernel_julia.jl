using LinearAlgebra
include("values.jl")

function score(left, right)
    product = dot(left, right)
    distance = sum(i -> abs2(left[i] - right[i]), eachindex(left, right))
    product + distance + product/(norm(left)*norm(right)) + sum(left)
end

function main(left, right, passes)
    first = score(left, right)
    started = time_ns()
    checksum = 0.0
    for pass in 1:passes
        checksum += score(left, right)
        left, right = right, left
    end
    elapsed = time_ns() - started
    println(checksum, '\n', elapsed, '\n', first)
end

main(LEFT, RIGHT, PASSES)
