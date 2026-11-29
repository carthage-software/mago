<?php

declare(strict_types=1);

class CyclicHierarchyA extends CyclicHierarchyB
{
    public int $value = 1;

    public function run(): void {}
}

class CyclicHierarchyB extends CyclicHierarchyA
{
    public int $value = 2;

    public function run(): void {}
}
