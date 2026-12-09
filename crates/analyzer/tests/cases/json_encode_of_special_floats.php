<?php

declare(strict_types=1);

/**
 * @return false
 */
function not_a_number(): false
{
    return json_encode(['ratio' => NAN]);
}

/**
 * @return false
 */
function infinity(): false
{
    return json_encode(INF);
}

/**
 * @param finite-float $ratio
 */
function ratio(float $ratio): string
{
    return json_encode($ratio);
}

/**
 * @return non-empty-string
 */
function count_value(int $count): string
{
    return json_encode(['count' => $count, 'items' => []]);
}

/**
 * @param list<string> $names
 *
 * @return non-empty-string
 */
function names(array $names): string
{
    $json = json_encode($names);
    if ($json === false) {
        return '[]';
    }

    return $json;
}

/**
 * @return non-empty-string
 */
function partial(): string
{
    return json_encode(INF, JSON_PARTIAL_OUTPUT_ON_ERROR) ?: '0';
}
