<?php

declare(strict_types=1);

function is_callable_literal_handler(int $x): int
{
    return $x;
}

/**
 * @param 'is_callable_literal_handler'|'strlen'|'is_callable_literal_missing' $name
 *
 * @return 'is_callable_literal_handler'|'strlen'
 */
function is_callable_keeps_names_of_functions(string $name): string
{
    if (is_callable($name)) {
        return $name;
    }

    return 'strlen';
}

/**
 * @param 'is_callable_literal_handler'|'strlen'|'is_callable_literal_missing' $name
 *
 * @return 'is_callable_literal_missing'
 */
function is_callable_negated_keeps_names_of_nothing(string $name): string
{
    if (!is_callable($name)) {
        return $name;
    }

    return 'is_callable_literal_missing';
}
