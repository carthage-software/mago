<?php

declare(strict_types=1);

function switch_fall_through_into_case(int $i): string
{
    switch ($i) {
        case 1:
            $value = 'one';
        case 2:
            return $value ?? 'unset';
    }

    return 'other';
}

function switch_fall_through_into_default(int $i): string
{
    switch ($i) {
        case 1:
            $value = 'one';
        default:
            return $value;
    }
}

function switch_fall_through_past_an_empty_case(int $i): string
{
    switch ($i) {
        case 1:
            $value = 'one';
        case 2:
        case 3:
            return $value ?? 'unset';
    }

    return 'other';
}

function switch_duplicate_case_is_reached_only_by_fall_through(int $i): string
{
    switch ($i) {
        case 1:
            $value = 'one';
        case 1:
            return $value;
    }

    return 'other';
}

function switch_never_matching_case_is_reached_only_by_fall_through(int $i): string
{
    switch ($i) {
        case 1:
            $value = 'one';
        case 'text':
            echo $value;
        case 2:
            return 'two';
    }

    return 'other';
}
