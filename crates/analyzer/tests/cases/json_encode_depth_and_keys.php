<?php

declare(strict_types=1);

function deeper_than_depth(): string
{
    $json = json_encode([[1]], 0, 1);
    if ($json === false) {
        return 'Maximum stack depth exceeded';
    }

    return $json;
}

function empty_array_at_depth_zero(): string
{
    $json = json_encode([], 0, 0);
    if ($json === false) {
        return 'Maximum stack depth exceeded';
    }

    return $json;
}

function depth_of_a_variable(int $depth): string
{
    $json = json_encode(['a' => 1], 0, $depth);
    if ($json === false) {
        return 'Maximum stack depth exceeded';
    }

    return $json;
}

function depth_that_wraps(): string
{
    $json = json_encode([], 0, 4294967296);
    if ($json === false) {
        return 'Maximum stack depth exceeded';
    }

    return $json;
}

function malformed_key(): string
{
    $json = json_encode(["\xff" => 1]);
    if ($json === false) {
        return 'Malformed UTF-8 characters';
    }

    return $json;
}

function surrogate_key(): string
{
    $json = json_encode(['a' => ["\xed\xa0\x80" => 1]]);
    if ($json === false) {
        return 'Malformed UTF-8 characters';
    }

    return $json;
}

function malformed_key_with_unknown_flags(int $flags): string
{
    $json = json_encode(["\xff" => 1], $flags);
    if ($json === false) {
        return 'Malformed UTF-8 characters';
    }

    return $json;
}

/**
 * @return non-empty-string
 */
function within_depth(): string
{
    return json_encode([[1]], 0, 2);
}

/**
 * @return non-empty-string
 */
function scalar_at_depth_zero(): string
{
    return json_encode(1, 0, 0);
}

/**
 * @return non-empty-string
 */
function partial_output_past_depth(): string
{
    return json_encode([[1]], JSON_PARTIAL_OUTPUT_ON_ERROR, 1);
}

/**
 * @return non-empty-string
 */
function valid_keys(): string
{
    return json_encode(["\u{e9}" => 1, 2 => 2, "\xf4\x8f\xbf\xbf" => 3]);
}

/**
 * @return non-empty-string
 */
function ignored_malformed_key(): string
{
    return json_encode(["\xff" => 1], JSON_INVALID_UTF8_IGNORE);
}

/**
 * @return non-empty-string
 */
function substituted_malformed_key(): string
{
    return json_encode(["\xff" => 1], JSON_INVALID_UTF8_SUBSTITUTE);
}

/**
 * @return non-empty-string
 */
function partial_output_malformed_key(): string
{
    return json_encode(["\xff" => 1], JSON_PARTIAL_OUTPUT_ON_ERROR);
}
