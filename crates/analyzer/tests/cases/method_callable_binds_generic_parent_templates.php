<?php

declare(strict_types=1);

/**
 * @template T
 *
 * @method static T make()
 */
abstract class MethodCallableBox
{
    public static function __callStatic(string $name, array $arguments): mixed
    {
        return null;
    }

    /**
     * @return T
     */
    abstract public function real(): mixed;
}

/**
 * @extends MethodCallableBox<int>
 */
abstract class MethodCallableIntBox extends MethodCallableBox
{
}

/**
 * @extends MethodCallableBox<string>
 */
abstract class MethodCallableStringBox extends MethodCallableBox
{
}

/**
 * @param callable(): int $callable
 */
function method_callable_take_int(callable $callable): int
{
    return $callable();
}

function method_callable_binds_generic_parent_templates(
    MethodCallableIntBox $int_box,
    MethodCallableStringBox $string_box,
): void {
    method_callable_take_int([$int_box, 'make']);
    method_callable_take_int([$int_box, 'real']);
    method_callable_take_int([MethodCallableIntBox::class, 'make']);
    method_callable_take_int('MethodCallableIntBox::make');
    // @mago-expect analysis:possibly-invalid-argument
    method_callable_take_int([$string_box, 'real']);
    // @mago-expect analysis:possibly-invalid-argument
    method_callable_take_int('MethodCallableStringBox::make');
}
