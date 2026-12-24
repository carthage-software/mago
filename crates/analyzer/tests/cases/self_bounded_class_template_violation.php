<?php

/** @template T of SelfBoundedViolationModel<T> */
abstract class SelfBoundedViolationModel
{
    /** @param T $other */
    abstract public function is(SelfBoundedViolationModel $other): bool;
}

/** @template M of SelfBoundedViolationModel<int> */
interface SelfBoundedViolationRepository
{
    /** @param M $model */
    public function add(SelfBoundedViolationModel $model): void;
}
