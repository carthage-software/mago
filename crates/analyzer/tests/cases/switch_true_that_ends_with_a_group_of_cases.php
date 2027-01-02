<?php

declare(strict_types=1);

/** @param 'a'|'b'|'c' $letter */
function returns_in_every_case(string $letter): int
{
    switch (true) {
        case $letter === 'a':
            return 1;
        case $letter === 'b':
        case $letter === 'c':
            return 2;
    }
}

function assigns_in_every_case(int|string|null $value): int
{
    switch (true) {
        case is_int($value):
            $result = 1;
            break;
        case is_string($value):
        case $value === null:
            $result = 2;
            break;
    }

    return $result;
}

// @mago-expect analysis:missing-return-statement
function leaves_out_an_empty_string(int|string|null $value): int
{
    switch (true) {
        case is_int($value):
            return 1;
        case is_string($value) && $value !== '':
        case $value === null:
            return 2;
    }
}

/** @return 'a'|'b' */
function next_letter(): string
{
    return rand(0, 1) === 1 ? 'a' : 'b';
}

function reads_a_new_letter_in_each_case(): int
{
    switch (true) {
        case ($letter = next_letter()) === 'a':
            return 1;
        case ($letter = next_letter()) === 'b':
            return 2;
    }

    // @mago-expect analysis:invalid-return-statement
    return 'reached';
}
