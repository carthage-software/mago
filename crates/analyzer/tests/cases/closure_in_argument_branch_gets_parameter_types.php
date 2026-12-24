<?php

declare(strict_types=1);

/**
 * @param callable(int): string $callback
 */
function closure_in_argument_branch_gets_parameter_types_take(callable $callback): string
{
    return $callback(1);
}

function closure_in_argument_branch_gets_parameter_types(bool $flag): string
{
    $first = closure_in_argument_branch_gets_parameter_types_take(
        $flag ? fn($value) => 'a' . ($value + 1) : fn($value) => 'b' . ($value + 1),
    );

    $second = closure_in_argument_branch_gets_parameter_types_take(match ($flag) {
        true => fn($value) => 'c' . ($value + 1),
        false => static function ($value): string {
            return 'd' . ($value + 1);
        },
    });

    return $first . $second;
}
