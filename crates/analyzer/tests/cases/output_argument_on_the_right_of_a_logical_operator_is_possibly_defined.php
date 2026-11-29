<?php

declare(strict_types=1);

function output_argument_right_of_or(bool $flag, string $input): int
{
    if ($flag || preg_match('/x/', $input, $matches) === 1) {
        if (!$flag) {
            return count($matches);
        }
    }

    return 0;
}

function output_argument_right_of_and_else(bool $flag, string $input): int
{
    if ($flag && preg_match('/x/', $input, $matches) === 1) {
        echo 1;
    } else {
        return count($matches);
    }

    return 0;
}

function output_argument_right_of_and_after(bool $flag, string $input): int
{
    if ($flag && preg_match('/x/', $input, $matches) === 1) {
        echo 1;
    }

    return count($matches);
}
