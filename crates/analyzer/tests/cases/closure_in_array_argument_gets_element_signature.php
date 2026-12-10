<?php

declare(strict_types=1);

/**
 * @template T
 *
 * @param list<callable(T): string> $callbacks
 * @param T $value
 */
function closure_in_array_argument_gets_element_signature_each(array $callbacks, mixed $value): string
{
    $result = '';
    foreach ($callbacks as $callback) {
        $result .= $callback($value);
    }

    return $result;
}

/**
 * @param list<array<string, callable(int): string>> $callbacks
 */
function closure_in_array_argument_gets_element_signature_nested(array $callbacks): void
{
    foreach ($callbacks as $group) {
        foreach ($group as $callback) {
            echo $callback(1);
        }
    }
}

function closure_in_array_argument_gets_element_signature(): string
{
    closure_in_array_argument_gets_element_signature_nested([['a' => fn($value) => 'a' . ($value + 1)]]);

    return closure_in_array_argument_gets_element_signature_each(
        [fn($value) => 'b' . ($value + 1), fn($value) => 'c' . ($value * 2)],
        1,
    );
}
