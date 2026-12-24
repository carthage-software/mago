<?php

declare(strict_types=1);

class InferredAssertionBase
{
    public function check(mixed $value): bool
    {
        return is_string($value);
    }
}

final class InferredAssertionChild extends InferredAssertionBase
{
    public function check(mixed $value): bool
    {
        $accepted = is_string($value) || is_int($value);

        return $accepted;
    }
}

function inferred_assertion_override(InferredAssertionChild $child, int|string $value): int|string
{
    if ($child->check($value)) {
        return $value;
    }

    return is_int($value) ? $value + 1 : $value;
}
