<?php

declare(strict_types=1);

final class User
{
    public ?string $name = null;

    /** @psalm-assert-if-true !null $this->name */
    public function hasName(): bool
    {
        return $this->name !== null;
    }
}

/**
 * @psalm-assert !null $other->name
 */
function assert_name(?User $user = null): void
{
}

/**
 * @psalm-assert-if-true int $other
 */
function is_integer_value(mixed $value): bool
{
    return is_int($value);
}

/**
 * @psalm-assert !null $user->name
 *
 * @throws InvalidArgumentException
 */
function assert_user_name(User $user): void
{
    if ($user->name === null) {
        throw new InvalidArgumentException('No name.');
    }
}
