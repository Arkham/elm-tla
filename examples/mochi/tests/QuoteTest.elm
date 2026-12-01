module QuoteTest exposing (suite)

import Expect
import Quote
import Test exposing (Test, describe, test)


suite : Test
suite =
    describe "The pet's quote"
        [ test "trims quotes longer than twenty words with an ellipsis" <|
            \() ->
                let
                    longQuote =
                        "One two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty twenty-one."
                in
                Expect.equal
                    (Just "One two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty…")
                    (Quote.excerpt longQuote |> Maybe.map Quote.toString)
        , test "keeps normal quotes whole" <|
            \() ->
                Expect.equal (Just "Simple things should be simple, complex things should be possible.")
                    (Quote.excerpt "Simple things  should be\nsimple, complex things should be possible." |> Maybe.map Quote.toString)
        , test "rejects blank quotes" <|
            \() -> Expect.equal Nothing (Quote.excerpt "   \n\t  ")
        ]
