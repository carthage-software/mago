<?php

/** @throws RuntimeException */
function risky(string $value, int $count): string
{
    if ($count > 1) {
        throw new RuntimeException($value);
    }

    return $value;
}

function piped(string $value): string
{
    return $value |> risky(?, 1); // @mago-expect analysis:unhandled-thrown-type
}

function piped_first_class_callable(string $value): string
{
    return $value |> trim(...) |> risky(?, 1); // @mago-expect analysis:unhandled-thrown-type
}

/** @throws RuntimeException */
function piped_documented(string $value): string
{
    return $value |> risky(?, 1);
}
