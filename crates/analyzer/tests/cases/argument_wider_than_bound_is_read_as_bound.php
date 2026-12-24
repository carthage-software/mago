<?php

declare(strict_types=1);

class WiderThanBoundAnimal {}

final class WiderThanBoundDog extends WiderThanBoundAnimal {}

/**
 * @template T of WiderThanBoundAnimal
 */
class WiderThanBoundBox
{
    /**
     * @param T $value
     */
    public function __construct(
        public mixed $value,
    ) {}
}

/**
 * @extends WiderThanBoundBox<WiderThanBoundAnimal>
 */
final class WiderThanBoundAnimalBox extends WiderThanBoundBox {}

/**
 * @extends WiderThanBoundBox<WiderThanBoundDog>
 */
final class WiderThanBoundDogBox extends WiderThanBoundBox {}

/**
 * @param WiderThanBoundBox<object> $_box
 *
 * @mago-expect analysis:invalid-template-parameter
 */
function argument_wider_than_bound_take(WiderThanBoundBox $_box): void {}

function argument_wider_than_bound_is_read_as_bound(WiderThanBoundAnimalBox $animals, WiderThanBoundDogBox $dogs): void
{
    argument_wider_than_bound_take($animals);
    // @mago-expect analysis:less-specific-argument
    argument_wider_than_bound_take($dogs);
}
