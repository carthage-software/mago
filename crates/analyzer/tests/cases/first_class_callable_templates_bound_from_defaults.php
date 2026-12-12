<?php

declare(strict_types=1);

final class DefaultBoundApple {}

final class DefaultBoundBasket
{
    /**
     * @param array<string, DefaultBoundApple> $apples
     */
    public function __construct(
        private array $apples,
    ) {}

    /**
     * @template TDefault
     *
     * @param TDefault $default
     *
     * @return DefaultBoundApple|TDefault
     */
    public function get(string $name, mixed $default = null): mixed
    {
        return $this->apples[$name] ?? $default;
    }
}

/**
 * @param list<DefaultBoundApple|null> $list
 */
function default_bound_expect_apple_or_null_list(array $list): void
{
    echo count($list);
}

/**
 * @param list<DefaultBoundApple> $list
 */
function default_bound_expect_apple_list(array $list): void
{
    echo count($list);
}

/**
 * @param list<string> $names
 */
function default_bound_map(DefaultBoundBasket $basket, array $names): void
{
    default_bound_expect_apple_or_null_list(array_map($basket->get(...), $names));
    default_bound_expect_apple_or_null_list(array_map($basket->get(...), ['a', 'b']));

    // @mago-expect analysis:possibly-invalid-argument
    default_bound_expect_apple_list(array_map($basket->get(...), $names));
}
