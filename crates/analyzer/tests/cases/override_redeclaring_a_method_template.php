<?php

declare(strict_types=1);

final class Widget
{
}

interface Factory
{
    /**
     * @template T of object
     *
     * @param class-string<T> $class
     *
     * @return T
     */
    public function make(string $class): object;
}

final class CachingFactory implements Factory
{
    /**
     * @template T of object
     *
     * @return T
     */
    public function make(string $class): object
    {
        return $this->make($class);
    }
}

interface Picker
{
    /**
     * @template T
     *
     * @param T $value
     * @param list<T> $list
     *
     * @return T
     */
    public function first(mixed $value, array $list): mixed;
}

final class ValuePicker implements Picker
{
    /**
     * @template T
     *
     * @param T $value
     */
    public function first(mixed $value, array $list): mixed
    {
        return $value;
    }
}

function make_widget(CachingFactory $factory): Widget
{
    return $factory->make(Widget::class);
}

function pick(ValuePicker $picker): int|string
{
    return $picker->first('a', [1]);
}
