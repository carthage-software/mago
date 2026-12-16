<?php

function validate(string $name): ?string
{
    return $name === '' ? 'The name is empty' : null;
}

/** @return int<0, max> */
function count_down(): int
{
    return rand(0, 9);
}

function truthy_value_assigned_in_an_elseif_condition(int $n): void
{
    $i = 'x';
    if ($n) {
        echo 'branch';
    } elseif ($i = rand(0, 1) ? 3 : 0) {
        echo 'elseif';
    }

    if ($i === 3) {
        echo 'three';
    }
}

function int_range_assigned_in_an_elseif_condition(int $n): void
{
    $i = 0;
    if ($n) {
        echo 'branch';
    } elseif ($i = count_down()) {
        echo 'elseif';
    }

    if ($i > 0) {
        echo 'positive';
    }
}

function reassigned_in_an_elseif_condition(string $name, bool $force): void
{
    $error = null;
    if ($force) {
        echo 'forced';
    } elseif (($error = validate($name)) !== null) {
        echo 'invalid';
    }

    if ($error !== null) {
        echo strlen($error);
    }
}
