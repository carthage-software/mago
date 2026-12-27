<?php

declare(strict_types=1);

namespace Mago\Tests\Sdk\Unit\Analyzer;

use Mago\Sdk\Analyzer\Type;
use Mago\Sdk\Analyzer\Type\AliasType;
use Mago\Sdk\Analyzer\Type\AnyObjectType;
use Mago\Sdk\Analyzer\Type\CallableSignature;
use Mago\Sdk\Analyzer\Type\CallableType;
use Mago\Sdk\Analyzer\Type\ClassLikeStringKind;
use Mago\Sdk\Analyzer\Type\ClassLikeStringType;
use Mago\Sdk\Analyzer\Type\ClassLikeStringVariant;
use Mago\Sdk\Analyzer\Type\FloatType;
use Mago\Sdk\Analyzer\Type\FloatTypeKind;
use Mago\Sdk\Analyzer\Type\GenericParent;
use Mago\Sdk\Analyzer\Type\GenericParentKind;
use Mago\Sdk\Analyzer\Type\ListType;
use Mago\Sdk\Analyzer\Type\ReferenceSelectorKind;
use Mago\Sdk\Analyzer\Type\ReferenceType;
use Mago\Sdk\Analyzer\Type\ReferenceTypeKind;
use Mago\Sdk\Analyzer\Type\ScalarType;
use Mago\Sdk\Analyzer\Type\ScalarTypeKind;
use Mago\Sdk\Analyzer\Type\StringCasing;
use Mago\Sdk\Analyzer\Type\StringLiteralKind;
use Mago\Sdk\Analyzer\Type\StringType;
use Mago\Sdk\Analyzer\Type\TypeFlags;
use Mago\Sdk\Internal\Analyzer\TypeCodec;
use Mago\Sdk\Internal\Protocol\PayloadReader;
use Mago\Sdk\Internal\Protocol\PayloadWriter;
use PHPUnit\Framework\TestCase;

use function count;

final class TypeEncodingTest extends TestCase
{
    public function testGlobalConstantFallbackRoundTrip(): void
    {
        $reference = new ReferenceType(
            ReferenceTypeKind::Global,
            null,
            null,
            null,
            null,
            'app\MODE_OBJECT',
            ReferenceSelectorKind::Fallback,
            'MODE_OBJECT',
        );
        $type = Type::fromAtomic($reference);
        $writer = new PayloadWriter();
        $writer->writeU32(0);
        TypeCodec::writeComplete($writer, $type);
        $reader = new PayloadReader($writer->finish());
        $decoded = TypeCodec::readComplete($reader);
        $reader->finish();

        self::assertEquals($reference, $decoded->atomicTypes[0]);
        self::assertSame($type->encode(), $decoded->encode());
    }

    public function testTypeDetailsRoundTrip(): void
    {
        $string = static fn(?bool $decimalInteger): ScalarType => new ScalarType(
            ScalarTypeKind::String,
            new StringType(
                StringLiteralKind::General,
                null,
                false,
                false,
                false,
                false,
                StringCasing::Unspecified,
                $decimalInteger,
            ),
        );
        $atomicTypes = [
            $string(null),
            $string(true),
            $string(false),
            new AliasType('App\Aliases', 'Plain'),
            new CallableType(new CallableSignature(false, true, [], null, null, [], static: true), null),
            new CallableType(new CallableSignature(false, true, [], null, null, [], pureBody: true), null),
            new ReferenceType(
                ReferenceTypeKind::Member,
                'App\Codes',
                null,
                null,
                null,
                'ERROR_*_FATAL',
                ReferenceSelectorKind::Pattern,
            ),
            new ScalarType(
                ScalarTypeKind::ClassLikeString,
                new ClassLikeStringType(
                    ClassLikeStringVariant::Generic,
                    ClassLikeStringKind::Class_,
                    parameterName: 'T',
                    definingEntity: new GenericParent(GenericParentKind::ArrayKey, 'array'),
                    constraint: new AnyObjectType(),
                ),
            ),
            new ScalarType(
                ScalarTypeKind::ClassLikeString,
                new ClassLikeStringType(ClassLikeStringVariant::Any, ClassLikeStringKind::ClassOrEnum),
            ),
        ];

        foreach ($atomicTypes as $atomicType) {
            $type = Type::fromAtomic($atomicType);
            $writer = new PayloadWriter();
            $writer->writeU32(0);
            TypeCodec::writeComplete($writer, $type);
            $reader = new PayloadReader($writer->finish());
            $decoded = TypeCodec::readComplete($reader);
            $reader->finish();

            self::assertSame($type->encode(), $decoded->encode());
            self::assertEquals($atomicType, $decoded->atomicTypes[0]);
        }
    }

    public function testStructuredTypeUsesCompleteEncoding(): void
    {
        $type = Type::fromAtomic(new ListType(Type::string(), null, null, true))->withFlags(
            new TypeFlags(possiblyUndefined: true),
        );
        $reader = new PayloadReader($type->encode());

        self::assertSame(20, $reader->readU8());
        self::assertSame(1 << 4, $reader->readU16());
        self::assertSame(1, $reader->readU32());
        self::assertSame(5, $reader->readU8());
        self::assertSame(1, $reader->readU8());
        self::assertSame(0, $reader->readU16());
        self::assertSame(1, $reader->readU32());
        self::assertSame(1, $reader->readU8());
        self::assertSame(7, $reader->readU8());
        self::assertSame(0, $reader->readU8());
        self::assertSame(0, $reader->readU8());
        self::assertSame(0, $reader->readU8());
        self::assertFalse($reader->readBoolean());
        self::assertFalse($reader->readBoolean());
        self::assertTrue($reader->readBoolean());
        $reader->finish();
    }

    public function testFloatSubtypesRoundTrip(): void
    {
        $types = [
            'finite-float' => [Type::finiteFloat(), [FloatTypeKind::Finite]],
            'positive-infinite-float' => [Type::positiveInfiniteFloat(), [FloatTypeKind::PositiveInfinite]],
            'negative-infinite-float' => [Type::negativeInfiniteFloat(), [FloatTypeKind::NegativeInfinite]],
            'nan-float' => [Type::nanFloat(), [FloatTypeKind::Nan]],
            'positive-infinite-float|negative-infinite-float' => [
                Type::infiniteFloat(),
                [FloatTypeKind::PositiveInfinite, FloatTypeKind::NegativeInfinite],
            ],
        ];

        foreach ($types as $description => [$type, $kinds]) {
            $writer = new PayloadWriter();
            $writer->writeU32(0);
            TypeCodec::writeComplete($writer, $type);
            $reader = new PayloadReader($writer->finish());
            $decoded = TypeCodec::readComplete($reader);
            $reader->finish();

            self::assertSame($description, (string) $type);
            self::assertCount(count($kinds), $decoded->atomicTypes);
            foreach ($kinds as $index => $kind) {
                $atomic = $decoded->atomicTypes[$index];
                self::assertInstanceOf(ScalarType::class, $atomic);
                self::assertInstanceOf(FloatType::class, $atomic->refinement);
                self::assertSame($kind, $atomic->refinement->kind);
            }
        }
    }
}
