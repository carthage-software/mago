<?php

declare(strict_types=1);

/**
 * @template T
 */
class InvariantBox
{
    /**
     * @param T $value
     */
    public function __construct(
        public mixed $value,
    ) {}
}

/**
 * @extends InvariantBox<string>
 */
final class InvariantStringBox extends InvariantBox
{
}

/**
 * @template-covariant T
 */
class CovariantBox
{
    /**
     * @param T $value
     */
    public function __construct(
        private mixed $value,
    ) {}

    /**
     * @return T
     */
    public function get(): mixed
    {
        return $this->value;
    }
}

/**
 * @extends CovariantBox<string>
 */
final class CovariantStringBox extends CovariantBox
{
}

/**
 * @param InvariantBox<int|string> $box
 */
function invariant_takes_box(InvariantBox $box): void
{
    $box->value = 1;
}

/**
 * @param InvariantBox<string> $box
 */
function invariant_takes_string_box(InvariantBox $box): string
{
    return $box->value;
}

/**
 * @param CovariantBox<int|string> $box
 */
function covariant_takes_box(CovariantBox $box): int|string
{
    return $box->get();
}

function invariant_calls(InvariantStringBox $strings, CovariantStringBox $covariant): void
{
    // @mago-expect analysis:invalid-argument
    invariant_takes_box($strings);
    echo invariant_takes_string_box($strings);
    echo covariant_takes_box($covariant);
}
