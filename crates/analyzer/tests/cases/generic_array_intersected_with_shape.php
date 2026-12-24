<?php

declare(strict_types=1);

final class Shapes
{
    public const USER = ['user_id' => 1];
}

/** @param array<string, int>&array{user_id: int} $row */
function literal_shape(array $row): int
{
    return $row['user_id'];
}

/** @param array<string, int>&Shapes::USER $row */
function constant_shape(array $row): int
{
    return $row['user_id'];
}

/** @param array<int, string>&array{user_id: int} $row */
function key_the_generic_array_forbids(array $row): int
{
    return count($row);
}
