<?php

declare(strict_types=1);

function whole_match(string $subject): string
{
    $match = [];
    if (preg_match('/(a)|(b)/', $subject, $match, PREG_UNMATCHED_AS_NULL) !== 1) {
        return '';
    }

    return array_key_exists(0, $match) ? strtoupper($match[0]) : '';
}

function one_group(string $subject): string
{
    $match = [];
    if (preg_match('/(a)|(b)/', $subject, $match, PREG_UNMATCHED_AS_NULL) !== 1) {
        return '';
    }

    // @mago-expect analysis:possibly-null-argument
    return array_key_exists(1, $match) ? strtoupper($match[1]) : '';
}

function whole_match_with_its_offset(string $subject): string
{
    $match = [];
    if (preg_match('/(a)|(b)/', $subject, $match, PREG_UNMATCHED_AS_NULL | PREG_OFFSET_CAPTURE) !== 1) {
        return '';
    }

    return array_key_exists(0, $match) ? strtoupper($match[0][0]) . $match[0][1] : '';
}
