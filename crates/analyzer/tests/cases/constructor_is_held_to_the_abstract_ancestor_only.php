<?php

declare(strict_types=1);

abstract class ConstructorHeldToAbstractA
{
    abstract public function __construct(int $a);
}

class ConstructorHeldToAbstractB extends ConstructorHeldToAbstractA
{
    public function __construct(int $a, int $b = 0)
    {
        echo $a + $b;
    }
}

class ConstructorHeldToAbstractC extends ConstructorHeldToAbstractB
{
    public function __construct(int|string $a)
    {
        echo $a;
    }
}

class ConstructorHeldToAbstractD extends ConstructorHeldToAbstractB
{
    // @mago-expect analysis:incompatible-parameter-type
    public function __construct(string $a)
    {
        echo $a;
    }
}
