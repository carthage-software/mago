<?php

declare(strict_types=1);

interface Legacy {}

interface Mock extends Legacy {}

interface MockFactory
{
    /**
     * @template T of object
     *
     * @return Legacy&Mock&T
     */
    public function make(): object;

    /**
     * @template T
     *
     * @param T $value
     *
     * @return Legacy&Mock&T
     */
    public function wrap(mixed $value): object;
}

function take_mock(Mock $mock): void
{
    echo $mock::class;
}

function pass_mocks(MockFactory $factory, mixed $value): void
{
    take_mock($factory->make());
    take_mock($factory->wrap($value));
}
