<?php

declare(strict_types=1);

function default_before_a_case(int $value): string
{
    switch (true) {
        default:
        case $value > 10:
            return 'a';
        case $value < 0:
            return 'b';
    }
}

function default_between_bodies(int $value): string
{
    $result = '';
    switch (true) {
        case $value > 10:
            $result .= '1';
        default:
            $result .= '2';
        case $value > 5:
            return $result . 'a';
        case $value < 0:
            return 'b';
    }
}

function default_after_a_body(int $value): string
{
    $result = '';
    switch (true) {
        case $value > 10:
            $result .= '1';
        default:
            $result .= '2';
            break;
        case $value < 0:
            return 'b';
    }

    return $result;
}

function default_for_a_call(string $value): string
{
    switch (strlen($value)) {
        default:
        case 1:
            return 'a';
        case 2:
            return 'b';
    }
}

function default_for_a_literal(int $value): string
{
    switch (5) {
        default:
        case $value:
            return 'a';
        case $value + 1:
            return 'b';
    }
}

function null_is_left_for_the_group(?int $value): int
{
    switch (true) {
        default:
        case $value === null:
            return $value ?? 0;
        case $value > 5:
            return $value;
    }
}

/** @param 'a'|'b'|'c' $name */
function names_left_after_the_group(string $name): string
{
    switch ($name) {
        default:
        case 'a':
            return 'a or other';
        case 'b':
            return $name;
        case 'c':
            return $name;
    }
}
