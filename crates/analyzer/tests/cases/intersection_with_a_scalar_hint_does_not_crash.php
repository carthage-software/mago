<?php

declare(strict_types=1);

interface IntersectionScalarContract {}

function intersection_with_scalar_hint(IntersectionScalarContract&int $value): void {}
